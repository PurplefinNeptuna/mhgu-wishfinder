//! What the welcome window's imitation panels draw, read from the user's game when the window opens: pieces of the
//! game's own textures (cut by `texture::Cut`, packed into one small atlas) and example names from the game's own
//! text tables in the game's language. Nothing of either ships with WishFinder.
use crate::{
    quest_build::{ArcTable, Romfs, arc_table, arc_unpack},
    texture::{Cut, Rect, rect},
};
use alloc::{format, string::String, vec, vec::Vec};

/// The textures, from the English resident archive (their pieces hold no text).
const TEXTURES: &str = "eng/arc/resident_eng.arc";
pub const ICON_ATLAS: &str = "eng\\GUI\\99_texture\\HD_cmn_icon_GSM_NOMIP";
const COUNTER_ATLAS: &str = "eng\\GUI\\99_texture\\HD_questCounter_BM_NOMIP";
const LOBBY_ATLAS: &str = "eng\\GUI\\99_texture\\HD_lobby00_BM_NOMIP";

/// The pieces, in `Piece` order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Piece {
    Ticket,
    Head,
    Pickaxe,
    Fish,
    Ore,
    Bone,
    Fluid,
    Glaive,
    /// The quest list's blue hunt icon.
    Hunt,
    /// The quest counter's star ribbon: a 26-texel notched cap, then a body to stretch.
    Ribbon,
    /// A quest row's paper tab, the same cap and body.
    Row,
    /// The smithy's pin shield.
    Shield,
}
pub const PIECES: usize = 12;
/// The icon atlas's 48-texel cells (from y 416, ten to a row) by `mIconType`, the quest pins' and the example items'.
const fn cell(icon: usize) -> Rect {
    rect((icon % 10) * 48, 416 + (icon / 10) * 48, 48, 48)
}
/// Per source: (archive entry, base width, pieces). Rectangles measured on the base game's atlases.
const SOURCES: [(&str, usize, &[(Piece, Rect)]); 3] = [
    (
        ICON_ATLAS,
        512,
        &[
            (Piece::Ticket, cell(36)),
            (Piece::Head, cell(13)),
            (Piece::Pickaxe, cell(21)),
            (Piece::Fish, cell(2)),
            (Piece::Ore, cell(9)),
            (Piece::Bone, cell(14)),
            (Piece::Fluid, cell(22)),
            (Piece::Glaive, cell(68)),
            (Piece::Hunt, rect(416, 352, 32, 32)),
        ],
    ),
    (COUNTER_ATLAS, 1024, &[(Piece::Ribbon, rect(0, 0, 72, 42)), (Piece::Row, rect(0, 48, 64, 35))]),
    (LOBBY_ATLAS, 512, &[(Piece::Shield, rect(425, 272, 20, 26))]),
];
/// The atlas the pieces are packed into, RGBA8.
pub const ATLAS_WIDTH: usize = 256;
pub const ATLAS_HEIGHT: usize = 144;

/// The example names, in the game's language, in these orders.
pub struct Names {
    /// The smithy list: Petrified Rod, Iron Bayonet, Bone Staff, Hortadent, Azure Bayonet, Wardance Cudgel, Fader Rod,
    /// Sand Anchor; then the Wishlist page's General's Bayonet, Sage Rod, Sturdy Glaive.
    pub weapons: Vec<String>,
    /// Dragonite Ore, Meldspar Ore, Monster Bone+, Avian Stoutbone, Elder Dragon Blood.
    pub items: Vec<String>,
    /// The game's price format (`%dz`), "Insect Glaive".
    pub common: Vec<String>,
    /// Hunter's Notes' rows: Control Type, Request Log, Hunter Info, Monster List, Weapon Controls, Manual.
    pub menu: Vec<String>,
    /// Eight G-rank quests of one star page.
    pub quests: Vec<String>,
}
/// (table, indices): the same index in every language's table (checked on all seven: equal string counts).
const TABLES: [(&str, &[usize]); 4] = [
    ("weapon13MsgData", &[6, 60, 108, 180, 72, 162, 30, 90, 74, 494, 126]),
    ("itemData", &[650, 662, 826, 842, 884]),
    ("CommonMsg", &[0, 98]),
    ("StartMenuMsg", &[530, 14, 15, 16, 17, 541]),
];
const QUESTS: [u32; 8] = [10754, 10756, 10759, 10760, 10762, 10763, 10764, 10765];
const QUEST_ARCHIVE: &str = "loc/arc/quest/gq.arc";

/// String `index` of a GMD text table: its string count at +0x18, the strings' byte size at +0x20, the strings
/// NUL-separated at the end of the file.
pub fn gmd_string(data: &[u8], index: usize) -> Option<&str> {
    if data.get(..4)? != b"GMD\0" {
        return None;
    }
    let word = |at: usize| Some(u32::from_le_bytes(data.get(at..at + 4)?.try_into().ok()?) as usize);
    let (count, size) = (word(0x18)?, word(0x20)?);
    if index >= count || size > data.len() {
        return None;
    }
    let text = &data[data.len() - size..];
    core::str::from_utf8(text.split(|&b| b == 0).nth(index)?).ok()
}

fn unpack(fs: &mut impl Romfs, path: &str, entry: &str) -> Result<Vec<u8>, &'static str> {
    let ArcTable::Records(records) = arc_table(fs, path) else { return Err("a game archive is missing") };
    let record = records.iter().find(|r| r.name == entry.as_bytes()).ok_or("a game text table is missing")?;
    arc_unpack(fs, path, record).ok().flatten().ok_or("a game text table did not unpack")
}

/// Whether the game's English text is a Korean patch's: the English CommonMsg table (13 KB in 1.4.0) holds a Hangul
/// syllable (U+AC00..U+D7A3). MHGU-Korean 1.0.5 (SD and HD) has 142 such strings of 198; the base game has none.
pub fn korean(fs: &mut impl Romfs) -> Result<bool, &'static str> {
    let data = unpack(fs, "eng/arc/resident_eng.arc", "eng\\table\\CommonMsg_eng")?;
    gmd_string(&data, 0).ok_or("a game text table is not the known layout")?;
    Ok((0..).map_while(|i| gmd_string(&data, i)).any(|s| s.chars().any(|c| ('\u{ac00}'..='\u{d7a3}').contains(&c))))
}

/// The example names in the game's language folder `code` (`lang::GAME_CODES`).
pub fn names(fs: &mut impl Romfs, code: &str) -> Result<Names, &'static str> {
    let archive = format!("{code}/arc/resident_{code}.arc");
    let mut found: Vec<Vec<String>> = Vec::new();
    for (table, indices) in TABLES {
        let data = unpack(fs, &archive, &format!("{code}\\table\\{table}_{code}"))?;
        found.push(indices.iter().map(|&i| gmd_string(&data, i).map(String::from).ok_or("a game text table is not the known layout")).collect::<Result<_, _>>()?);
    }
    let quests = QUESTS
        .iter()
        .map(|id| {
            let data = unpack(fs, QUEST_ARCHIVE, &format!("{code}\\quest\\questData\\questData_{id:07}_{code}"))?;
            gmd_string(&data, 0).map(String::from).ok_or("a game text table is not the known layout")
        })
        .collect::<Result<_, _>>()?;
    let mut found = found.into_iter();
    Ok(Names {
        weapons: found.next().unwrap_or_default(),
        items: found.next().unwrap_or_default(),
        common: found.next().unwrap_or_default(),
        menu: found.next().unwrap_or_default(),
        quests,
    })
}

/// The pieces packed into one `ATLAS_WIDTH` x `ATLAS_HEIGHT` RGBA8 atlas, and each piece's place in it.
pub struct Atlas {
    pub pixels: Vec<u8>,
    pub places: [Rect; PIECES],
}

/// Rows of pieces left to right, a new row when one is full: the pieces' order puts the 48-texel cells first.
fn pack(sizes: &[(usize, usize)]) -> Option<Vec<Rect>> {
    let (mut x, mut y, mut row) = (0, 0, 0);
    let mut out = Vec::new();
    for &(w, h) in sizes {
        if x + w > ATLAS_WIDTH {
            (x, y, row) = (0, y + row, 0);
        }
        if y + h > ATLAS_HEIGHT {
            return None;
        }
        out.push(rect(x, y, w, h));
        (x, row) = (x + w, row.max(h));
    }
    Some(out)
}

/// Cut every piece from the game's textures, streaming each entry (`Romfs::inflate_each`).
pub fn atlas(fs: &mut impl Romfs) -> Result<Atlas, &'static str> {
    let ArcTable::Records(records) = arc_table(fs, TEXTURES) else { return Err("the game's resident archive is missing") };
    let mut pieces: Vec<(Piece, Rect, Vec<u8>)> = Vec::new();
    for (entry, base, wanted) in SOURCES {
        let record = records.iter().find(|r| r.name == entry.as_bytes()).ok_or("a game texture is missing")?;
        let rects: Vec<Rect> = wanted.iter().map(|&(_, r)| r).collect();
        let mut cut = Cut::new(base, &rects);
        let read = fs.inflate_each(TEXTURES, record.offset, record.size, record.unpacked, &mut |at, bytes| cut.feed(at, bytes));
        let out = cut.finish().ok_or(if read { "a game texture is not the known layout" } else { "a game texture did not unpack" })?;
        pieces.extend(wanted.iter().zip(out).map(|(&(piece, r), pixels)| (piece, r, pixels)));
    }
    pieces.sort_by_key(|(piece, _, _)| *piece as usize);
    let places = pack(&pieces.iter().map(|(_, r, _)| (r.w, r.h)).collect::<Vec<_>>()).ok_or("the pieces do not fit the atlas")?;
    let mut pixels = vec![0u8; ATLAS_WIDTH * ATLAS_HEIGHT * 4];
    for ((_, r, data), place) in pieces.iter().zip(&places) {
        for y in 0..r.h {
            let to = ((place.y + y) * ATLAS_WIDTH + place.x) * 4;
            pixels[to..to + r.w * 4].copy_from_slice(&data[y * r.w * 4..(y + 1) * r.w * 4]);
        }
    }
    Ok(Atlas { pixels, places: places.try_into().map_err(|_| "a piece is missing")? })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_piece_fits_the_atlas_once_in_piece_order() {
        let mut sizes: Vec<(Piece, Rect)> = SOURCES.iter().flat_map(|(_, _, p)| p.iter().copied()).collect();
        assert_eq!(sizes.len(), PIECES);
        sizes.sort_by_key(|(p, _)| *p as usize);
        assert!(sizes.iter().enumerate().all(|(i, (p, _))| *p as usize == i));
        let places = pack(&sizes.iter().map(|(_, r)| (r.w, r.h)).collect::<Vec<_>>()).unwrap();
        for (i, a) in places.iter().enumerate() {
            assert!(a.x + a.w <= ATLAS_WIDTH && a.y + a.h <= ATLAS_HEIGHT);
            for b in &places[i + 1..] {
                assert!(a.x + a.w <= b.x || b.x + b.w <= a.x || a.y + a.h <= b.y || b.y + b.h <= a.y, "{a:?} {b:?}");
            }
        }
    }
    #[test]
    fn a_gmd_string_by_index() {
        let mut gmd = vec![0u8; 0x28];
        gmd[..4].copy_from_slice(b"GMD\0");
        gmd[0x18..0x1c].copy_from_slice(&3u32.to_le_bytes());
        let text = "%dz\0Insect Glaive\0刀\0".as_bytes();
        gmd[0x20..0x24].copy_from_slice(&(text.len() as u32).to_le_bytes());
        gmd.extend_from_slice(text);
        assert_eq!(gmd_string(&gmd, 1), Some("Insect Glaive"));
        assert_eq!(gmd_string(&gmd, 2), Some("刀"));
        assert_eq!(gmd_string(&gmd, 3), None);
        assert_eq!(gmd_string(&gmd[1..], 0), None);
    }
}
