//! The game's own item icons for the welcome window's legend, read from the user's game files: the grey
//! art the quest pins use (`HD_cmn_icon_GSM_NOMIP`, atlas ID 21 of `counter.gui`), which the game tints by
//! colour. Nothing of it ships.
use crate::quest_build::{ArcTable, Romfs, arc_table, arc_unpack_within};
use alloc::vec::Vec;

/// The atlas is the same in every language's `resident` archive; English is in every install.
pub const ATLAS_PATH: &str = "eng/arc/resident_eng.arc";
pub const ATLAS_ENTRY: &[u8] = b"eng\\GUI\\99_texture\\HD_cmn_icon_GSM_NOMIP";
/// `rTexture`: a 24-byte header, then 512x1024 RGBA8 texels in the Tegra block-linear layout
/// (64-byte by 8-row GOBs, 16 GOBs to a block).
const HEADER: usize = 24;
const WIDTH: usize = 512;
const HEIGHT: usize = 1024;
const BLOCK_GOBS: usize = 16;
/// The atlas holds each icon twice: 32-texel cells from the top (`mIconType`, ten to a row, as the pins
/// read it) and 48-texel cells from y 416 in the same order. Checked by eye on the four cells below.
pub const CELL: usize = 48;
const LARGE_TOP: usize = 416;
const PER_ROW: usize = 10;
/// Ticket, monster head, pickaxe, fish: the pins' shapes (`quests::shape`).
pub const ICONS: [usize; 4] = [36, 13, 21, 2];
/// The cells side by side, RGBA8: `ICONS.len() * CELL` wide, `CELL` high.
pub const STRIP_BYTES: usize = ICONS.len() * CELL * CELL * 4;

/// Byte offset of texel (x, y) in the block-linear data.
fn texel(x: usize, y: usize) -> usize {
    let bx = x * 4;
    let gobs_per_row = WIDTH * 4 / 64;
    let block = (y / (8 * BLOCK_GOBS)) * gobs_per_row + bx / 64;
    let gob = block * BLOCK_GOBS + (y % (8 * BLOCK_GOBS)) / 8;
    let (gx, gy) = (bx % 64, y % 8);
    gob * 512 + (gx / 32) * 256 + (gy / 2) * 64 + ((gx % 32) / 16) * 32 + (gy % 2) * 16 + gx % 16
}

/// The four cells from a whole `rTexture` entry; None unless it is the known size and magic.
pub fn strip(tex: &[u8]) -> Option<Vec<u8>> {
    if tex.len() != HEADER + WIDTH * HEIGHT * 4 || &tex[..4] != b"TEX\0" {
        return None;
    }
    let texels = &tex[HEADER..];
    let width = ICONS.len() * CELL;
    let mut out = alloc::vec![0u8; STRIP_BYTES];
    for (k, &icon) in ICONS.iter().enumerate() {
        let (x0, y0) = ((icon % PER_ROW) * CELL, LARGE_TOP + (icon / PER_ROW) * CELL);
        for y in 0..CELL {
            for x in 0..CELL {
                let from = texel(x0 + x, y0 + y);
                let to = (y * width + k * CELL + x) * 4;
                out[to..to + 4].copy_from_slice(&texels[from..from + 4]);
            }
        }
    }
    Some(out)
}

/// Read and cut the cells. The entry unpacks to 2 MiB once; the strip is 36 KiB.
pub fn load(fs: &mut impl Romfs) -> Result<Vec<u8>, &'static str> {
    let ArcTable::Records(records) = arc_table(fs, ATLAS_PATH) else { return Err("the game's icon archive is missing") };
    let record = records.iter().find(|r| r.name == ATLAS_ENTRY).ok_or("the game's icon atlas is missing")?;
    let tex = arc_unpack_within(fs, ATLAS_PATH, record, HEADER + WIDTH * HEIGHT * 4)
        .ok()
        .flatten()
        .ok_or("the game's icon atlas did not unpack")?;
    strip(&tex).ok_or("the game's icon atlas is not the known layout")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn texel_addresses_cover_the_atlas_once() {
        let mut seen = alloc::vec![false; WIDTH * HEIGHT];
        for y in 0..HEIGHT {
            for x in 0..WIDTH {
                let at = texel(x, y);
                assert_eq!(at % 4, 0);
                assert!(!core::mem::replace(&mut seen[at / 4], true), "({x}, {y})");
            }
        }
    }
    #[test]
    fn the_strip_holds_each_cell_in_order() {
        // Each texel holds its own coordinates, tiled the way the game stores them.
        let mut tex = alloc::vec![0u8; HEADER + WIDTH * HEIGHT * 4];
        tex[..4].copy_from_slice(b"TEX\0");
        for y in 0..HEIGHT {
            for x in 0..WIDTH {
                let at = HEADER + texel(x, y);
                tex[at..at + 4].copy_from_slice(&[(x & 0xff) as u8, (x >> 8) as u8, (y & 0xff) as u8, (y >> 8) as u8]);
            }
        }
        let out = strip(&tex).unwrap();
        let width = ICONS.len() * CELL;
        for (k, &icon) in ICONS.iter().enumerate() {
            for (x, y) in [(0, 0), (CELL - 1, CELL - 1), (7, 30)] {
                let at = (y * width + k * CELL + x) * 4;
                let (ax, ay) = (out[at] as usize | (out[at + 1] as usize) << 8, out[at + 2] as usize | (out[at + 3] as usize) << 8);
                assert_eq!((ax, ay), ((icon % PER_ROW) * CELL + x, LARGE_TOP + (icon / PER_ROW) * CELL + y));
            }
        }
        assert!(strip(&tex[..tex.len() - 1]).is_none());
        tex[0] = b'X';
        assert!(strip(&tex).is_none());
    }
}
