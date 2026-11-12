//! The game's own item icons for the welcome window's legend, read from the user's game files: the grey
//! art the quest pins use (`HD_cmn_icon_GSM_NOMIP`, atlas ID 21 of `counter.gui`), which the game tints by
//! colour. Nothing of it ships. The file is whatever the game itself loads, a mod's copy included, and a mod
//! may ship it larger (Modern Weapon Controls' `resident_eng.arc` holds a 1024x2048 one), so the size comes
//! from the header and the entry is streamed: only the four cells are kept.
use crate::quest_build::{ArcTable, Romfs, arc_table};
use alloc::vec::Vec;

/// The atlas is in every language's `resident` archive; English is in every install.
pub const ATLAS_PATH: &str = "eng/arc/resident_eng.arc";
pub const ATLAS_ENTRY: &[u8] = b"eng\\GUI\\99_texture\\HD_cmn_icon_GSM_NOMIP";
/// `rTexture`: `TEX\0`, a 24-byte header whose byte 13 is the format (7: RGBA8) and whose word at +8 holds the
/// mip count (bits 0..5), width (bits 6..18) and height (bits 19..31); then level 0 in the Tegra block-linear
/// layout (64-byte by 8-row GOBs, 16 GOBs to a block).
const HEADER: usize = 24;
const RGBA8: u8 = 7;
const BLOCK_GOBS: usize = 16;
/// At the base size, 512x1024, each icon is there twice: 32-texel cells from the top (`mIconType`, ten to a
/// row, as the pins read it) and 48-texel cells from y 416 in the same order. A larger atlas scales all of it
/// (checked on the 1024x2048 one: 96-texel cells from y 832). Checked by eye on the four cells below.
const BASE_WIDTH: usize = 512;
const CELL: usize = 48;
const LARGE_TOP: usize = 416;
const PER_ROW: usize = 10;
/// Ticket, monster head, pickaxe, fish: the pins' shapes (`quests::shape`).
pub const ICONS: [usize; 4] = [36, 13, 21, 2];

/// Byte offset of texel (x, y) in block-linear data `width` texels wide.
fn texel(width: usize, x: usize, y: usize) -> usize {
    let bx = x * 4;
    let block = (y / (8 * BLOCK_GOBS)) * (width * 4 / 64) + bx / 64;
    let gob = block * BLOCK_GOBS + (y % (8 * BLOCK_GOBS)) / 8;
    let (gx, gy) = (bx % 64, y % 8);
    gob * 512 + (gx / 32) * 256 + (gy / 2) * 64 + ((gx % 32) / 16) * 32 + (gy % 2) * 16 + gx % 16
}

/// The cells as the entry streams past: the header first, then each wanted texel (4 bytes, which a piece
/// boundary may split) copied when its bytes arrive.
pub struct Cut {
    header: [u8; HEADER],
    /// (offset in the entry, offset in the strip), by entry offset.
    plan: Vec<(usize, usize)>,
    next: usize,
    strip: Vec<u8>,
    cell: usize,
    bad: bool,
}
impl Default for Cut {
    fn default() -> Self {
        Self { header: [0; HEADER], plan: Vec::new(), next: 0, strip: Vec::new(), cell: 0, bad: false }
    }
}
impl Cut {
    fn start(&mut self) {
        let word = u32::from_le_bytes(self.header[8..12].try_into().unwrap()) as usize;
        let (mips, width, height) = (word & 63, (word >> 6) & 0x1fff, word >> 19);
        let scale = width / BASE_WIDTH;
        if &self.header[..4] != b"TEX\0" || self.header[13] != RGBA8 || mips == 0 || width % BASE_WIDTH != 0
            || !(1..=4).contains(&scale) || height != 2 * width
        {
            self.bad = true;
            return;
        }
        let cell = CELL * scale;
        let strip_width = ICONS.len() * cell;
        self.cell = cell;
        self.strip = alloc::vec![0; strip_width * cell * 4];
        self.plan = Vec::with_capacity(ICONS.len() * cell * cell);
        for (k, &icon) in ICONS.iter().enumerate() {
            let (x0, y0) = ((icon % PER_ROW) * cell, LARGE_TOP * scale + (icon / PER_ROW) * cell);
            for y in 0..cell {
                for x in 0..cell {
                    self.plan.push((HEADER + texel(width, x0 + x, y0 + y), (y * strip_width + k * cell + x) * 4));
                }
            }
        }
        self.plan.sort_unstable();
    }
    /// The entry's bytes from `at`. False once the header shows another layout.
    pub fn feed(&mut self, at: usize, bytes: &[u8]) -> bool {
        let end = at + bytes.len();
        if at < HEADER {
            let n = (HEADER - at).min(bytes.len());
            self.header[at..at + n].copy_from_slice(&bytes[..n]);
            if at + n == HEADER {
                self.start();
            }
        }
        while !self.bad && self.next < self.plan.len() {
            let (from, to) = self.plan[self.next];
            if from >= end {
                break;
            }
            let (lo, hi) = (from.max(at), (from + 4).min(end));
            if lo < hi {
                self.strip[to + (lo - from)..to + (hi - from)].copy_from_slice(&bytes[lo - at..hi - at]);
            }
            if from + 4 > end {
                break;
            }
            self.next += 1;
        }
        !self.bad
    }
    /// The strip (`ICONS.len()` cells side by side, RGBA8) and its cell size, once every texel arrived.
    pub fn finish(self) -> Option<(Vec<u8>, usize)> {
        (!self.bad && self.cell != 0 && self.next == self.plan.len()).then_some((self.strip, self.cell))
    }
}

/// The cells from a whole `rTexture` entry.
pub fn strip(tex: &[u8]) -> Option<(Vec<u8>, usize)> {
    let mut cut = Cut::default();
    cut.feed(0, tex);
    cut.finish()
}

/// Read and cut the cells, streaming the entry.
pub fn load(fs: &mut impl Romfs) -> Result<(Vec<u8>, usize), &'static str> {
    let ArcTable::Records(records) = arc_table(fs, ATLAS_PATH) else { return Err("the game's icon archive is missing") };
    let record = records.iter().find(|r| r.name == ATLAS_ENTRY).ok_or("the game's icon atlas is missing")?;
    let mut cut = Cut::default();
    let read = fs.inflate_each(ATLAS_PATH, record.offset, record.size, record.unpacked, &mut |at, bytes| cut.feed(at, bytes));
    if cut.bad {
        return Err("the game's icon atlas is not the known layout");
    }
    if !read {
        return Err("the game's icon atlas did not unpack");
    }
    cut.finish().ok_or("the game's icon atlas ended early")
}

#[cfg(test)]
mod tests {
    use super::*;
    /// A tiled atlas `scale` times the base size whose texels hold their own coordinates.
    fn atlas(scale: usize) -> Vec<u8> {
        let (w, h) = (BASE_WIDTH * scale, 2 * BASE_WIDTH * scale);
        let mut tex = alloc::vec![0u8; HEADER + w * h * 4];
        tex[..4].copy_from_slice(b"TEX\0");
        tex[13] = RGBA8;
        tex[8..12].copy_from_slice(&((1 | w << 6 | h << 19) as u32).to_le_bytes());
        for y in 0..h {
            for x in 0..w {
                let at = HEADER + texel(w, x, y);
                tex[at..at + 4].copy_from_slice(&[(x & 0xff) as u8, (x >> 8) as u8, (y & 0xff) as u8, (y >> 8) as u8]);
            }
        }
        tex
    }
    fn check(out: &[u8], cell: usize, scale: usize) {
        assert_eq!(cell, CELL * scale);
        let width = ICONS.len() * cell;
        for (k, &icon) in ICONS.iter().enumerate() {
            for (x, y) in [(0, 0), (cell - 1, cell - 1), (7, 30)] {
                let at = (y * width + k * cell + x) * 4;
                let (ax, ay) = (out[at] as usize | (out[at + 1] as usize) << 8, out[at + 2] as usize | (out[at + 3] as usize) << 8);
                assert_eq!((ax, ay), ((icon % PER_ROW) * cell + x, LARGE_TOP * scale + (icon / PER_ROW) * cell + y));
            }
        }
    }
    #[test]
    fn texel_addresses_cover_the_atlas_once() {
        let (w, h) = (BASE_WIDTH, 2 * BASE_WIDTH);
        let mut seen = alloc::vec![false; w * h];
        for y in 0..h {
            for x in 0..w {
                let at = texel(w, x, y);
                assert_eq!(at % 4, 0);
                assert!(!core::mem::replace(&mut seen[at / 4], true), "({x}, {y})");
            }
        }
    }
    #[test]
    fn the_strip_holds_each_cell_at_the_base_and_double_size() {
        for scale in [1, 2] {
            let (out, cell) = strip(&atlas(scale)).unwrap();
            check(&out, cell, scale);
        }
    }
    #[test]
    fn pieces_of_any_size_give_the_same_strip_even_split_inside_a_texel() {
        let tex = atlas(1);
        let whole = strip(&tex).unwrap();
        for piece in [1, 3, 4093, 65536] {
            let mut cut = Cut::default();
            for (i, chunk) in tex.chunks(piece).enumerate() {
                assert!(cut.feed(i * piece, chunk));
            }
            assert_eq!(cut.finish().unwrap(), whole, "{piece}");
        }
    }
    #[test]
    fn another_layout_or_a_short_entry_is_refused() {
        let tex = atlas(1);
        assert!(strip(&tex[..tex.len() / 2]).is_none());
        let mut other = tex.clone();
        other[13] = 0x17;
        assert!(strip(&other).is_none());
        let mut wrong = tex.clone();
        wrong[8..12].copy_from_slice(&((1 | 500 << 6 | 1000 << 19) as u32).to_le_bytes());
        assert!(strip(&wrong).is_none());
    }
}
