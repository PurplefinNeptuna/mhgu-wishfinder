//! The game's lists read: MHGU Definitive Edition packages, carve and break records, pop lists.
use super::*;

/// One MH4P package: its monster (0 in a map's), `BUI` chunks by tag byte and `FI3U` chunk, empty for none.
pub(super) struct Package {
    pub(super) monster: u16,
    pub(super) chunks: BTreeMap<u8, Lists>,
    pub(super) fish: Vec<u8>,
}

/// Reads a package: magic, u16, u16 chunk count, name, u32 monster at 0x1c, then {char[4] tag, u32 offset, u32 size}
/// chunks from 0x20. None: not a package.
pub(super) fn de_package(fs: &mut impl Romfs, path: &str) -> Option<Package> {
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
    let (mut chunks, mut fish) = (BTreeMap::new(), Vec::new());
    for c in table.chunks_exact(12) {
        let (offset, size) = (u32_at(c, 4)?, u32_at(c, 8)? as usize);
        let fishing = &c[..4] == b"FI3U";
        if !fishing && &c[..3] != b"BUI" || !held(fs, path, offset, size) || chunks.contains_key(&c[3]) {
            continue;
        }
        let mut data = vec![0u8; size];
        if !fs.read(path, offset, &mut data) {
            continue;
        }
        if fishing {
            fish = data;
        } else if let Some(record) = de_bui_chunk(monster, &data) {
            chunks.insert(c[3], bui_lists(&record));
        }
    }
    Some(Package { monster, chunks, fish })
}

/// Adds a Definitive Edition map's own fish to `out`: u32 count, then 36-byte rows {u8 area folder, u8 area, u8 bait,
/// u8 mFishingLv bits, up to 8 {u8 percent, u8, u16 item}, ended by percent 255}. False: another layout, nothing added.
/// The mod does not document it; read from 7.0.0-pre.1's packages.
pub(super) fn de_fish(out: &mut Fishing, d: &[u8]) -> bool {
    if u32_at(d, 0).is_none_or(|count| d.len() != 4 + count as usize * 36) {
        return false;
    }
    for r in d[4..].chunks_exact(36) {
        let rows = r[4..].chunks_exact(4).take_while(|e| e[0] != 255);
        let list = drops(rows.map(|e| (u16::from_le_bytes([e[2], e[3]]), e[0])));
        for level in (0..8).filter(|level| r[3] & 1 << level != 0) {
            add_fish(out, r[0], r[1], r[2], level, list.clone());
        }
    }
    true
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

/// A carve file `hagi_sN`: each slot of `mIndexTable` (+4, 22 bytes) starts a list in the 80 entries at +26 that runs
/// to rate 255. The lists by slot.
pub(super) fn hagi_lists(d: &[u8]) -> Lists {
    let mut out = Lists::new();
    // Slot 0 has no reader.
    for slot in 1..22 {
        let Some(&start) = d.get(4 + slot) else { break };
        let rows = (start as usize..80).map_while(|k| {
            let rate = *d.get(26 + k * 4).filter(|&&rate| rate != 255)?;
            Some((u16_at(d, 26 + k * 4 + 2)?, rate))
        });
        let list = drops(rows);
        if !list.is_empty() {
            out.push((slot as u8, list));
        }
    }
    out
}

/// How `monster` gives the list in carve file slot `slot` at Deviant level `level`, None when that quest cannot reach
/// it. The readers add the level for a Deviant only (`main+0x5c970`).
///
/// - Carves (`main+0xaba9c`): slot 1, 4 or 7 for carve point type 0, 1, 2, plus the level.
/// - Drops (`main+0xac0ec`): slot 10 + v, v picked by the monster's state. Nightcloak Malfestio (0x44f) has two per
///   level, and Redhelm Arzuros (0x43c) takes no level.
/// - Shed in the fight (`main+0xabe08`): slot 16 + v. Only Thunderlord Zinogre (0x439) takes the level.
pub fn slot_way(monster: u16, level: u8, slot: u8) -> Option<u16> {
    let level = if deviant(monster) { level } else { 0 };
    let carve = |first: u8, way: u16| (slot == first + level).then_some(way);
    match slot {
        1..=3 => carve(1, BODY),
        4..=6 => carve(4, TAIL),
        7..=9 => carve(7, SEVERED),
        10..=15 => {
            let v = slot - 10;
            match monster {
                0x44f => (v / 2 == level).then_some(DROP + v as u16 % 2),
                0x43c => Some(DROP + v as u16),
                _ if deviant(monster) => (v == level).then_some(DROP),
                _ => Some(DROP + v as u16),
            }
        }
        16..=21 if monster == 0x439 => (slot - 16 == level).then_some(SHED),
        16..=21 => Some(SHED + slot as u16 - 16),
        _ => None,
    }
}

/// How a `rBui` code gives its list at Deviant level `level`: 10 is the capture, 20 to 60 a break of part
/// code / 10 - 1. A Deviant adds its level in quests of rank 2 and 4 (writer `main+0x3a6f54`).
pub fn code_way(monster: u16, rank: u8, level: u8, code: u8) -> Option<u16> {
    let level = if deviant(monster) && matches!(rank, 2 | 4) { level } else { 0 };
    match code / 10 {
        _ if code % 10 != level => None,
        1 => Some(CAPTURE),
        tens @ 2..=6 => Some(BREAK + tens as u16 - 1),
        _ => None,
    }
}

/// A pop list's two lists of points, each point's items: {u32 offset, u32 count} tables at 0x24 and 0x24 + size of
/// the first, each point's draws {u8 rate, u8, u16 item} ending at rate 255.
pub(super) fn pop_points(d: &[u8]) -> Option<[Vec<Drops>; 2]> {
    let (c1, s1, c2) = (u32_at(d, 0x10)? as usize, u32_at(d, 0x14)? as usize, u32_at(d, 0x1c)? as usize);
    let mut out: [Vec<Drops>; 2] = Default::default();
    for (n, (base, count)) in [(0x24usize, c1), (0x24usize.checked_add(s1)?, c2)].into_iter().enumerate() {
        for i in 0..count {
            let (o, c) = (u32_at(d, base + i * 8)? as usize, u32_at(d, base + i * 8 + 4)? as usize);
            let mut rows = Vec::new();
            for e in 0..c {
                let at = base.checked_add(o)?.checked_add(e * 4)?;
                let rate = *d.get(at)?;
                if rate == 255 {
                    break;
                }
                rows.push((u16_at(d, at + 2)?, rate));
            }
            out[n].push(drops(rows));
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
    for a in 0..areas {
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

/// One `rBui` record's lists by code: u16 `mEmType`, 18 pairs {u8 code, u8 count}, 106 {u8 rate, u8 num, u16 item}.
/// A section starts after every earlier pair's count + 1 and rolls until rate 255, as the lookup `main+0x354484` and
/// the roll in `main+0x3828e8` read it; only the first pair of a code is reached.
pub fn bui_lists(r: &[u8]) -> Lists {
    let mut out = Lists::new();
    let mut position = 0usize;
    for j in 0..18 {
        let (code, count) = (r[2 + j * 2], r[3 + j * 2] as usize);
        if code != 0 && position < 106 && out.iter().all(|(c, _)| *c != code) {
            let rows = (position..106).map(|k| 38 + k * 4).map_while(|at| {
                (r[at] != 255).then(|| (u16::from_le_bytes([r[at + 2], r[at + 3]]), r[at]))
            });
            out.push((code, drops(rows)));
        }
        position += count + 1;
        if position >= 106 {
            break;
        }
    }
    out
}
