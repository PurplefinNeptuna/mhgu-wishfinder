//! Item origins and gathering areas: MHGU Definitive Edition packages, carve and break records, pop lists.
use super::*;

/// One MH4P package's monster and `BUI` chunks by tag byte (`BUI0`..`BUI9`, `BUI `): magic, u16, u16 chunk count,
/// name, u32 monster at 0x1c, then {char[4] tag, u32 offset, u32 size} chunks from 0x20. None: not a package.
pub(super) fn de_package(fs: &mut impl Romfs, path: &str) -> Option<(u16, BTreeMap<u8, Masks>)> {
    let mut head = [0u8; 0x20];
    if !fs.read(path, 0, &mut head) || &head[..4] != b"MH4P" {
        return None;
    }
    let count = u16_at(&head, 6)? as usize;
    let monster = u16::try_from(u32_at(&head, 0x1c)?).ok()?;
    let mut table = vec![0u8; count * 12];
    if !fs.read(path, 0x20, &mut table) {
        return None;
    }
    let mut chunks = BTreeMap::new();
    for c in table.chunks_exact(12) {
        let (offset, size) = (u32_at(c, 4)?, u32_at(c, 8)? as usize);
        if &c[..3] != b"BUI" || size > ENTRY_MAX || chunks.contains_key(&c[3]) {
            continue;
        }
        let mut data = vec![0u8; size];
        if fs.read(path, offset, &mut data)
            && let Some(record) = de_bui_chunk(monster, &data)
        {
            chunks.insert(c[3], bui_record(&record));
        }
    }
    Some((monster, chunks))
}

/// One MH4P `BUI` chunk as the game's 462-byte rBui record, as DE's lookup builds it: u32 sections (at most 18),
/// u32 records (at most 106), u8 codes[n], u8 counts[n], padding to 4 bytes, then the records; anything else is
/// refused.
pub(super) fn de_bui_chunk(monster: u16, c: &[u8]) -> Option<Vec<u8>> {
    let (sections, records) = (u32_at(c, 0)? as usize, u32_at(c, 4)? as usize);
    if sections > 18 || records > 106 {
        return None;
    }
    let head = 8 + ((2 * sections + 3) & !3);
    let data = c.get(head..head + records * 4)?;
    let mut r = vec![0u8; BUI_RECORD];
    r[..2].copy_from_slice(&monster.to_le_bytes());
    for j in 0..sections {
        r[2 + j * 2] = *c.get(8 + j)?;
        r[3 + j * 2] = *c.get(8 + sections + j)?;
    }
    r[38..38 + data.len()].copy_from_slice(data);
    Some(r)
}

pub(super) fn merge(into: &mut Masks, from: &Masks) {
    for (item, bits) in from {
        *into.entry(*item).or_default() |= bits;
    }
}

/// u16 count, then {u16 item, u16 value} sorted by item.
pub(super) fn pairs(out: &mut Vec<u8>, masks: &Masks) {
    out.extend_from_slice(&(masks.len() as u16).to_le_bytes());
    for (item, value) in masks {
        out.extend_from_slice(&item.to_le_bytes());
        out.extend_from_slice(&value.to_le_bytes());
    }
}

/// Carve table slot -> origin: 1..3 body, 4..6 tail, 7..9 another severed part (carve point types 0..2 plus the
/// Hyper shift, `main+0xaba9c`), 10..15 dropped (`main+0xac0ec`), 16..21 shed in the fight (`main+0xabe08`).
pub(super) const fn slot_origin(slot: usize) -> u16 {
    match slot {
        1..=3 => BODY,
        4..=6 => TAIL,
        7..=9 => SEVERED,
        10..=15 => DROP,
        16..=21 => SHED,
        _ => 0,
    }
}

/// Item -> origin bits of one `hagi_sN`: each slot of `mIndexTable` (+4, 22 bytes) starts a list in the 80
/// entries at +26 that runs to rate 255.
pub(super) fn hagi_origins(d: &[u8]) -> Masks {
    let mut items = Masks::new();
    for slot in 0..22 {
        let (Some(&start), bit) = (d.get(4 + slot), slot_origin(slot)) else { break };
        if start == 255 || bit == 0 {
            continue;
        }
        for k in start as usize..80 {
            let (Some(&rate), Some(item)) = (d.get(26 + k * 4), u16_at(d, 26 + k * 4 + 2)) else { break };
            if rate == 255 {
                break;
            }
            if rate != 0 && item != 0 {
                *items.entry(item).or_default() |= bit;
            }
        }
    }
    items
}

/// A pop list's two point lists (each point's item set): {u32 offset, u32 count} tables at 0x24 and 0x24 + size of
/// the first, each point's draws {u8 rate, u8, u16 item} ending at rate 255.
pub(super) fn pop_points(d: &[u8]) -> Option<[Vec<BTreeSet<u16>>; 2]> {
    let (c1, s1, c2) = (u32_at(d, 0x10)? as usize, u32_at(d, 0x14)? as usize, u32_at(d, 0x1c)? as usize);
    let mut out: [Vec<BTreeSet<u16>>; 2] = Default::default();
    for (n, (base, count)) in [(0x24usize, c1), (0x24usize.checked_add(s1)?, c2)].into_iter().enumerate() {
        for i in 0..count {
            let (o, c) = (u32_at(d, base + i * 8)? as usize, u32_at(d, base + i * 8 + 4)? as usize);
            let mut items = BTreeSet::new();
            for e in 0..c {
                let at = base.checked_add(o)?.checked_add(e * 4)?;
                let rate = *d.get(at)?;
                let item = u16_at(d, at + 2)?;
                if rate == 255 {
                    break;
                }
                if item != 0 {
                    items.insert(item);
                }
            }
            out[n].push(items);
        }
    }
    Some(out)
}

/// `rItemPopSet`: per area, the first list's points (section 1, byte 0 of each 36-byte record) and the second list's
/// points with weight above 0 (section 3, 6-byte entries {weight, point, ...}), as `main+0x31a5a0` and `main+0x31ad2c`
/// read them. Head 0x34 bytes (area count at 8); sections at 0x34, 0x34 + word 7 and 0x34 + word 10.
pub(super) fn pop_areas(d: &[u8]) -> Option<Vec<[BTreeSet<u8>; 2]>> {
    let areas = u32_at(d, 8)? as usize;
    let s3 = 0x34 + u32_at(d, 40)? as usize;
    let mut out = Vec::new();
    for a in 0..areas.min(16) {
        let (o, c) = (u32_at(d, 0x34 + a * 8)? as usize, u32_at(d, 0x34 + a * 8 + 4)? as usize);
        let mut first = BTreeSet::new();
        for i in 0..c {
            first.insert(*d.get(0x34 + o + i * 36)?);
        }
        let (o3, c3) = (u32_at(d, s3 + a * 8)? as usize, u32_at(d, s3 + a * 8 + 4)? as usize);
        let mut second = BTreeSet::new();
        for i in 0..c3 {
            let (off, m) = (u32_at(d, s3 + o3 + i * 8)? as usize, u32_at(d, s3 + o3 + i * 8 + 4)? as usize);
            for k in 0..m {
                if *d.get(s3 + off + k * 6)? != 0 {
                    second.insert(*d.get(s3 + off + k * 6 + 1)?);
                }
            }
        }
        out.push([first, second]);
    }
    Some(out)
}

/// One `rBui` record's item -> origin bits: u16 `mEmType`, 18 pairs {u8 code, u8 count}, 106 {u8 rate, u8 num,
/// u16 item}. Code 10..12 is capture, 20..62 a break of part code / 10 - 1, the Hyper value added on top (writer
/// `main+0x3a6f54`). A section starts after every earlier pair's count + 1 and rolls until rate 255, as the lookup
/// `main+0x354484` and the roll in `main+0x3828e8` read it; only the first pair of a code is reached.
pub fn bui_record(r: &[u8]) -> Masks {
    let mut items = Masks::new();
    let mut seen = BTreeSet::new();
    let mut position = 0usize;
    for j in 0..18 {
        let (code, count) = (r[2 + j * 2], r[3 + j * 2] as usize);
        if code != 0 && position < 106 && seen.insert(code) {
            let bit = if code < 20 { CAPTURE } else { BREAK << (code / 10 - 2).min(4) };
            for k in position..106 {
                let at = 38 + k * 4;
                let (rate, item) = (r[at], u16::from_le_bytes([r[at + 2], r[at + 3]]));
                if rate == 255 {
                    break;
                }
                if rate != 0 && item != 0 {
                    *items.entry(item).or_default() |= bit;
                }
            }
        }
        position += count + 1;
        if position >= 106 {
            break;
        }
    }
    items
}
