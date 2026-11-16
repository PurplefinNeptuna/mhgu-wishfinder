//! What the welcome window's imitation panels draw, read from the user's game when the window opens: pieces of the
//! game's own textures (cut by `texture::Cut`, packed into one small atlas) and example names from the game's own
//! text tables in the game's language. Nothing of either ships with WishFinder.
use crate::{
    quest_build::{ArcTable, Fingerprint, Romfs, arc_table, arc_unpack},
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
#[derive(Debug, PartialEq, Eq)]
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

/// The files a saved copy depends on, by the game's language folder `code`: the welcome pictures' textures and the
/// names' two archives. A mod's edit that keeps every size is not seen, as with the quest table.
pub fn sources(code: &str) -> [String; 3] {
    [String::from(TEXTURES), format!("{code}/arc/resident_{code}.arc"), String::from(QUEST_ARCHIVE)]
}
/// The saved copy's fingerprint: the language, each source's (path, size), and what is cut and looked up (the
/// rectangles, table indices and quests), so a change to those builds the copy again without a version bump.
pub fn fingerprint(code: &str, sizes: &[(String, u64)]) -> u64 {
    let mut f = Fingerprint::default();
    f.bytes(CACHE_MAGIC);
    f.bytes(code.as_bytes());
    for (path, size) in sizes {
        f.file(path, *size);
    }
    f.bytes(format!("{:?}{:?}{:?}{ATLAS_WIDTH}x{ATLAS_HEIGHT}", SOURCES.map(|(e, b, p)| (e, b, p)), TABLES, QUESTS).as_bytes());
    f.value()
}
/// The saved copy, `savedata:/WishFinder/welcome.bin`: `WFWI`, u64 fingerprint, the atlas's places as u16 x, y, w, h,
/// its pixels, then each name list (`Names` order) as a u16 count and u16-length UTF-8 strings.
pub const CACHE_MAGIC: &[u8; 4] = b"WFWI";
pub fn cache_bytes(fingerprint: u64, atlas: &Atlas, names: &Names) -> Vec<u8> {
    let mut out = Vec::with_capacity(atlas.pixels.len() + 1024);
    out.extend_from_slice(CACHE_MAGIC);
    out.extend_from_slice(&fingerprint.to_le_bytes());
    for r in &atlas.places {
        for v in [r.x, r.y, r.w, r.h] {
            out.extend_from_slice(&(v as u16).to_le_bytes());
        }
    }
    out.extend_from_slice(&atlas.pixels);
    for list in [&names.weapons, &names.items, &names.common, &names.menu, &names.quests] {
        out.extend_from_slice(&(list.len() as u16).to_le_bytes());
        for name in list {
            out.extend_from_slice(&(name.len() as u16).to_le_bytes());
            out.extend_from_slice(name.as_bytes());
        }
    }
    out
}
/// Reads a saved copy front to back; None past its end.
struct Reader<'a>(&'a [u8]);
impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let (head, rest) = (self.0.get(..n)?, &self.0[n..]);
        self.0 = rest;
        Some(head)
    }
    fn u16(&mut self) -> Option<usize> {
        Some(u16::from_le_bytes(self.take(2)?.try_into().ok()?) as usize)
    }
}
/// The atlas and names in a saved copy, only for this fingerprint and only when the whole file is as written.
pub fn from_cache(bytes: &[u8], fingerprint: u64) -> Option<(Atlas, Names)> {
    let mut r = Reader(bytes);
    if r.take(4)? != CACHE_MAGIC || u64::from_le_bytes(r.take(8)?.try_into().ok()?) != fingerprint {
        return None;
    }
    let mut places = [rect(0, 0, 0, 0); PIECES];
    for place in &mut places {
        *place = rect(r.u16()?, r.u16()?, r.u16()?, r.u16()?);
        if place.x + place.w > ATLAS_WIDTH || place.y + place.h > ATLAS_HEIGHT {
            return None;
        }
    }
    let pixels = r.take(ATLAS_WIDTH * ATLAS_HEIGHT * 4)?.to_vec();
    let mut list = || -> Option<Vec<String>> {
        (0..r.u16()?).map(|_| { let len = r.u16()?; core::str::from_utf8(r.take(len)?).ok().map(String::from) }).collect()
    };
    let names = Names { weapons: list()?, items: list()?, common: list()?, menu: list()?, quests: list()? };
    r.0.is_empty().then_some((Atlas { pixels, places }, names))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_saved_copy_reads_back_only_whole_and_for_its_fingerprint() {
        let places = pack(&[(48, 48); PIECES]).unwrap().try_into().unwrap();
        let atlas = Atlas { pixels: (0..ATLAS_WIDTH * ATLAS_HEIGHT * 4).map(|i| i as u8).collect(), places };
        let list = |s: &[&str]| s.iter().map(|s| String::from(*s)).collect::<Vec<_>>();
        let names = Names { weapons: list(&["Bone Staff", "刀"]), items: list(&[]), common: list(&["%dz"]), menu: list(&["Manual"]), quests: list(&["A", "B"]) };
        let bytes = cache_bytes(7, &atlas, &names);
        let (back, back_names) = from_cache(&bytes, 7).unwrap();
        assert!(back.pixels == atlas.pixels && back.places == atlas.places && back_names == names);
        assert!(from_cache(&bytes, 8).is_none());
        assert!(from_cache(&bytes[..bytes.len() - 1], 7).is_none());
        assert!(from_cache(&[bytes.as_slice(), &[0]].concat(), 7).is_none());
        let sizes = |n| vec![(String::from("eng/arc/resident_eng.arc"), n)];
        assert_ne!(fingerprint("eng", &sizes(1)), fingerprint("eng", &sizes(2)));
        assert_ne!(fingerprint("eng", &sizes(1)), fingerprint("fre", &sizes(1)));
    }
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
