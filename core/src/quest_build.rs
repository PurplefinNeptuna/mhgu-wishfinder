//! Build the quest table (`quests::Table` bytes) from the game's own files, as
//! `scripts/generate_quests.py` does from a dump: the same files, the same rules and the same
//! bytes. The plugin runs it over `app:/` (the RomFS with every mod's layer) at the first start
//! and whenever the fingerprint of the files it reads changes; the result is saved beside the
//! save (`cache_bytes`).
//!
//! Paths are relative to `nativeNX/`. An ARC 17 file is a 12-byte header (`ARC\0`, u16 version,
//! u16 count) and `count` 80-byte entries {64-byte name, u32 type, u32 packed size, u32 flags,
//! u32 offset}; every entry read here is one zlib stream whose unpacked size is
//! `flags & 0x1fff_ffff` (all 14,154 of them in 1.4.0 plus MHGU Definitive Edition 2.0.0).
use crate::quests::{MAGIC, SOURCES, VERSION};
use alloc::{
    collections::{BTreeMap, BTreeSet},
    format,
    string::String,
    vec,
    vec::Vec,
};

const TYPE_MIB: u32 = 0x1bbf_d18e;
const TYPE_LINK: u32 = 0x00e0_bb1c;
const TYPE_REM: u32 = 0x5b3c_302d;
const TYPE_ESL: u32 = 0x32ca_92f8;
const TYPE_HAGI: u32 = 0x33a8_4e14;
const TYPE_IPL: u32 = 0x25fd_693f;
const TYPE_FISH: u32 = 0x3e0e_02fc;
/// `rBui`: capture and part break rewards, `quest\bui\bui_s0..4`, one 462-byte record per monster variant.
const TYPE_BUI: u32 = 0x0ab5_4515;
const BUI_RECORD: usize = 462;
/// `rStageAreaInfo`: per area, typed points; kinds 10 and 11 are fishing spots (24 of the fish table's 25
/// map-area pairs hold one, no other area does). Points from +0x1c, 28 bytes each, the kind at +16.
const TYPE_SIS: u32 = 0x0653_75d5;
const FISHING_SPOTS: [u16; 2] = [10, 11];
/// questLink slot names, in file order: 15 slots of 20 bytes after an 8-byte header, the name at +4.
const LINK: [&str; 15] =
    ["b1", "b2", "b3", "b4", "b5", "z1", "z2", "z3", "rem1", "rem2", "add1", "add2", "sub", "supp", "plus"];
const FISH_ITEM_BASE: u16 = 362;
/// The largest entry read is the fishing table, 15,008 bytes; anything far past that is not ours.
const ENTRY_MAX: usize = 1 << 20;
const ENTRY: usize = 80;

pub const QUEST_DIR: &str = "loc/arc/quest";
pub const ENEMY_DIR: &str = "arc/enemy";
pub const MAP_DIR: &str = "loc/arc/stage/map_com";
pub const QUEST_LIST: &str = "loc/arc/quest.arc";
pub const RESULT_LIST: &str = "loc/arc/result.arc";

/// The game's files, read-only.
pub trait Romfs {
    /// Fill all of `out` from `path` at `offset`. False when the file is absent or shorter.
    fn read(&mut self, path: &str, offset: u32, out: &mut [u8]) -> bool;
    /// Unpack one zlib stream into exactly `out`. False on any other outcome.
    fn inflate(&mut self, packed: &[u8], out: &mut [u8]) -> bool;
}

/// Why a build stopped. The table stays unbuilt; nothing partial is published.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    /// `loc/arc/quest.arc` or its fishing table is absent or not the known layout.
    QuestList,
    /// A zlib stream did not unpack to its recorded size.
    Inflate,
}

impl Error {
    pub const fn message(self) -> &'static str {
        match self {
            Error::QuestList => "the game's quest list file has no readable fishing table",
            Error::Inflate => "a game file did not unpack",
        }
    }
}

/// `q*.arc`, as the generator's `glob('q*.arc')` picks quest files.
pub fn quest_file(name: &str) -> bool {
    name.len() >= 5 && name.starts_with('q') && name.ends_with(".arc")
}

struct Entry {
    name: Vec<u8>,
    kind: u32,
    data: Vec<u8>,
}

enum Read {
    Absent,
    /// Not an ARC 17 file, or an entry past the file: the generator stops on these.
    Malformed,
    Entries(Vec<Entry>),
}

fn u16_at(d: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(d.get(at..at + 2)?.try_into().ok()?))
}
fn u32_at(d: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(d.get(at..at + 4)?.try_into().ok()?))
}
fn until_nul(bytes: &[u8]) -> &[u8] {
    bytes.split(|&b| b == 0).next().unwrap_or(&[])
}

/// One ARC table record: its name, type, and where its zlib stream lies.
pub struct ArcRecord {
    pub name: Vec<u8>,
    pub kind: u32,
    size: usize,
    unpacked: usize,
    offset: u32,
}

pub enum ArcTable {
    Absent,
    /// Not an ARC 17 file, or a table past the file.
    Malformed,
    Records(Vec<ArcRecord>),
}

/// The ARC table alone, so a large archive costs only its 80 bytes per entry.
pub fn arc_table(fs: &mut impl Romfs, path: &str) -> ArcTable {
    let mut head = [0u8; 12];
    if !fs.read(path, 0, &mut head) {
        return ArcTable::Absent;
    }
    if &head[..4] != b"ARC\0" || u16_at(&head, 4) != Some(17) {
        return ArcTable::Malformed;
    }
    let count = u16_at(&head, 6).unwrap_or(0) as usize;
    let mut table = vec![0u8; count * ENTRY];
    if !fs.read(path, 12, &mut table) {
        return ArcTable::Malformed;
    }
    ArcTable::Records(
        table
            .chunks_exact(ENTRY)
            .map(|r| ArcRecord {
                name: until_nul(&r[..64]).to_vec(),
                kind: u32_at(r, 64).unwrap_or(0),
                size: u32_at(r, 68).unwrap_or(0) as usize,
                unpacked: (u32_at(r, 72).unwrap_or(0) & 0x1fff_ffff) as usize,
                offset: u32_at(r, 76).unwrap_or(0),
            })
            .collect(),
    )
}

/// One record's bytes, unpacked. Ok(None) when it lies past the file or is implausibly large.
pub fn arc_unpack(fs: &mut impl Romfs, path: &str, record: &ArcRecord) -> Result<Option<Vec<u8>>, Error> {
    if record.size > ENTRY_MAX || record.unpacked > ENTRY_MAX {
        return Ok(None);
    }
    let mut packed = vec![0u8; record.size];
    if !fs.read(path, record.offset, &mut packed) {
        return Ok(None);
    }
    let mut data = vec![0u8; record.unpacked];
    if !fs.inflate(&packed, &mut data) {
        return Err(Error::Inflate);
    }
    Ok(Some(data))
}

/// The ARC table and only the wanted entries, so a large archive stays cheap.
fn entries(fs: &mut impl Romfs, path: &str, wanted: &[u32]) -> Result<Read, Error> {
    let records = match arc_table(fs, path) {
        ArcTable::Absent => return Ok(Read::Absent),
        ArcTable::Malformed => return Ok(Read::Malformed),
        ArcTable::Records(records) => records,
    };
    let mut out = Vec::new();
    for record in records.into_iter().filter(|r| wanted.contains(&r.kind)) {
        let Some(data) = arc_unpack(fs, path, &record)? else { return Ok(Read::Malformed) };
        out.push(Entry { name: record.name, kind: record.kind, data });
    }
    Ok(Read::Entries(out))
}

struct Mib {
    quest: u32,
    map: u8,
    hagi: u8,
    pick: u8,
    fish: u8,
    monsters: [u16; 5],
    intruder: [bool; 5],
}

/// The quest file's fixed head; offsets as `generate_quests.py` `mib` reads them.
fn mib(d: &[u8]) -> Option<Mib> {
    let quest = u32_at(d, 12)?;
    let map = *d.get(20)?;
    let (hagi, pick, fish) = (*d.get(46)?, *d.get(47)?, *d.get(48)?);
    let mut monsters = [0u16; 5];
    for (k, m) in monsters.iter_mut().enumerate() {
        *m = u16_at(d, 100 + 13 * k)?;
    }
    // Zako tables, EmSet, BossRush and Appear records end at 165 + 39; then mStrayRand,
    // mStrayStartTime, mStrayStartRand, mStrayLimit_3..5 and mStrayRand_3..5.
    let stray = d.get(204..213)?;
    let mut intruder = [false; 5];
    for k in 0..3 {
        // Slots 3..5 form a pool main+0x3ab588 weights by mStrayRand_3..5; main+0x3aca9c lets an
        // intruder come when rand % 100 < mStrayRand. A pool of one at 100 and 100 always comes.
        let (rand, chance) = (stray[0], stray[6 + k]);
        intruder[2 + k] = rand > 0 && chance > 0 && !(rand == 100 && chance == 100);
    }
    Some(Mib { quest, map, hagi, pick, fish, monsters, intruder })
}

/// (flag, rows of (item, weight)). A frame ends at weight 255; a flag-0 frame takes no rows.
fn frames(d: &[u8]) -> Option<Vec<(u8, Vec<(u16, u8)>)>> {
    let mut out = Vec::new();
    let mut position = 0usize;
    for j in 0..8 {
        let (flag, count) = (*d.get(8 + j * 2)?, *d.get(9 + j * 2)? as usize);
        if flag == 0 {
            continue;
        }
        let mut rows = Vec::new();
        for e in 0..count {
            let at = 24 + (position + e) * 4;
            let (item, weight) = (u16_at(d, at)?, *d.get(at + 3)?);
            if weight == 255 {
                break;
            }
            rows.push((item, weight));
        }
        out.push((flag, rows));
        position += count + 1;
    }
    Some(out)
}

type Lists = [BTreeSet<u16>; SOURCES];

/// The quest's own monster carve tables by rank digit, from `em*.arc` / `ems*.arc`.
type Carves = BTreeMap<u8, BTreeSet<u16>>;
/// Capture and part break items by `bui_s` digit, then by `mEmType`.
type Breaks = BTreeMap<u8, BTreeMap<u16, BTreeSet<u16>>>;
/// A map's gathering tables by the entry name's last `_` part.
type Gathering = Vec<(Vec<u8>, BTreeSet<u16>)>;

pub struct Builder {
    files: Vec<String>,
    next: usize,
    fish: Option<Vec<Fish>>,
    breaks: Option<Breaks>,
    carves: BTreeMap<String, Carves>,
    gathering: BTreeMap<u8, Gathering>,
    spots: BTreeMap<u8, BTreeSet<u8>>,
    records: BTreeMap<u32, Lists>,
    /// Files the generator would stop on: a quest, monster or map file it cannot read.
    pub skipped: u32,
}

impl Builder {
    /// `names` are the file names in `QUEST_DIR`; only `q*.arc` are read, in byte order.
    pub fn new(names: impl IntoIterator<Item = String>) -> Self {
        let mut files: Vec<String> = names.into_iter().filter(|n| quest_file(n)).collect();
        files.sort();
        files.dedup();
        Self {
            files,
            next: 0,
            fish: None,
            breaks: None,
            carves: BTreeMap::new(),
            gathering: BTreeMap::new(),
            spots: BTreeMap::new(),
            records: BTreeMap::new(),
            skipped: 0,
        }
    }

    pub fn total(&self) -> usize {
        self.files.len()
    }

    pub fn done(&self) -> usize {
        self.next
    }

    /// Read up to `budget` quest files. Ok(true) once every file is read.
    pub fn step(&mut self, fs: &mut impl Romfs, budget: usize) -> Result<bool, Error> {
        if self.fish.is_none() {
            self.fish = Some(fish_table(fs)?);
        }
        if self.breaks.is_none() {
            let breaks = self.bui_tables(fs)?;
            self.breaks = Some(breaks);
        }
        for _ in 0..budget {
            let Some(name) = self.files.get(self.next).cloned() else { break };
            self.next += 1;
            let path = format!("{QUEST_DIR}/{name}");
            match self.quest(fs, &path)? {
                Some(Some((quest, lists))) => {
                    self.records.insert(quest, lists);
                }
                Some(None) => {}
                None => self.skipped += 1,
            }
        }
        Ok(self.next >= self.files.len())
    }

    /// The table bytes, records sorted by quest ID, each list sorted.
    pub fn finish(&self) -> Vec<u8> {
        let mut head = Vec::new();
        head.extend_from_slice(MAGIC);
        head.extend_from_slice(&VERSION.to_le_bytes());
        head.extend_from_slice(&(self.records.len() as u32).to_le_bytes());
        let mut offset = 12 + self.records.len() * 8;
        let mut body = Vec::new();
        for (quest, lists) in &self.records {
            head.extend_from_slice(&quest.to_le_bytes());
            head.extend_from_slice(&(offset as u32).to_le_bytes());
            for items in lists {
                body.extend_from_slice(&(items.len() as u16).to_le_bytes());
                for item in items {
                    body.extend_from_slice(&item.to_le_bytes());
                }
                offset += 2 + items.len() * 2;
            }
        }
        head.extend_from_slice(&body);
        head
    }

    /// None: unreadable (skipped). Some(None): not a quest (no quest data or no link entry).
    #[allow(clippy::type_complexity)]
    fn quest(&mut self, fs: &mut impl Romfs, path: &str) -> Result<Option<Option<(u32, Lists)>>, Error> {
        let found = match entries(fs, path, &[TYPE_MIB, TYPE_LINK, TYPE_REM, TYPE_ESL])? {
            Read::Entries(found) => found,
            Read::Absent | Read::Malformed => return Ok(None),
        };
        let (Some(data), Some(link)) = (
            found.iter().find(|e| e.kind == TYPE_MIB),
            found.iter().find(|e| e.kind == TYPE_LINK),
        ) else {
            return Ok(Some(None));
        };
        let Some(mut m) = mib(&data.data) else { return Ok(None) };
        let (mut gather_map, mut fish_areas) = (m.map, None);
        if let Some((swaps, alias)) = crate::definitive_edition::quest(m.quest)
            && swaps.iter().all(|(stand, _)| m.monsters.contains(stand))
        {
            // The mod swaps each stand-in boss for its monster at spawn, and on the alias stage loads its area.
            for monster in m.monsters.iter_mut() {
                if let Some(&(_, real)) = swaps.iter().find(|(stand, _)| stand == monster) {
                    *monster = real;
                }
            }
            if let Some((stage, folder)) = alias
                && stage == m.map
                && fs.read(&format!("{MAP_DIR}/m{folder:02}.arc"), 0, &mut [0; 4])
            {
                gather_map = folder;
                fish_areas = Some(self.fishing_spots(fs, folder)?);
            }
        }
        let mut names: BTreeMap<&str, &[u8]> = BTreeMap::new();
        for (i, slot) in LINK.iter().enumerate() {
            let at = 8 + i * 20 + 4;
            let Some(name) = link.data.get(at..at + 16) else { return Ok(None) };
            names.insert(slot, until_nul(name));
        }
        // Later entries of one name replace earlier ones, as a dict does.
        let mut rems: BTreeMap<&[u8], &[u8]> = BTreeMap::new();
        for e in found.iter().filter(|e| e.kind == TYPE_REM) {
            let base = e.name.rsplit(|&b| b == b'\\').next().unwrap_or(&e.name);
            rems.insert(base, &e.data);
        }
        let mut lists: Lists = Default::default();
        for slot in ["rem1", "rem2", "add1", "add2", "sub"] {
            let Some(d) = rems.get(names[slot]).filter(|d| !d.is_empty()) else { continue };
            let Some(frames) = frames(d) else { return Ok(None) };
            for (flag, rows) in frames {
                let live: Vec<(u16, u8)> = rows.into_iter().filter(|r| r.1 > 0).collect();
                lists[1].extend(live.iter().map(|r| r.0).filter(|&i| i != 0));
                // getMainRewards forces the first entry of a flag-1 frame into slot 0, and flag 3
                // always rolls once. Item 0 with weight can roll nothing.
                if matches!(slot, "rem1" | "rem2") && flag == 1 && live.first().is_some_and(|r| r.0 != 0) {
                    lists[0].insert(live[0].0);
                }
                let kinds: BTreeSet<u16> = live.iter().map(|r| r.0).collect();
                if matches!(slot, "add1" | "add2") && flag == 3 && kinds.len() == 1 && !kinds.contains(&0) {
                    lists[0].extend(kinds);
                }
            }
        }
        for (&monster, &intruder) in m.monsters.iter().zip(&m.intruder) {
            if monster == 0 {
                continue;
            }
            let name = format!("em{:03}_{:02}", monster & 0xff, monster >> 8);
            let mut items = self.carve(fs, &name, m.hagi)?;
            if let Some(more) = self.breaks.as_ref().and_then(|b| b.get(&m.hagi)?.get(&monster)) {
                items.extend(more);
            }
            lists[if intruder { 4 } else { 2 }].extend(items);
        }
        for e in found.iter().filter(|e| e.kind == TYPE_ESL) {
            let d = &e.data;
            for k in 0..14 {
                let Some(offset) = u32_at(d, 8 + k * 4).map(|o| o as usize) else { return Ok(None) };
                if offset == 0 || d.get(offset..offset + 4) != Some(b"ESD\0") {
                    continue;
                }
                let Some(count) = u16_at(d, offset + 8) else { return Ok(None) };
                for i in 0..count as usize {
                    let Some(member) = u16_at(d, offset + 10 + i * 36) else { return Ok(None) };
                    if member >> 8 == 0x10 {
                        let name = format!("ems{:03}_00", member & 0xff);
                        let items = self.carve(fs, &name, m.hagi)?;
                        lists[3].extend(items);
                    }
                }
            }
        }
        lists[5] = self.gather(fs, gather_map, m.pick)?;
        lists[6] = self
            .fish
            .iter()
            .flatten()
            .filter(|f| f.map == m.map && f.level == m.fish && fish_areas.as_ref().is_none_or(|a: &BTreeSet<u8>| a.contains(&f.area)))
            .flat_map(|Fish { rates, .. }| rates.iter().enumerate().filter(|(_, v)| **v != 0).map(|(i, _)| FISH_ITEM_BASE + i as u16))
            .collect();
        Ok(Some(Some((m.quest, lists))))
    }

    fn carve(&mut self, fs: &mut impl Romfs, name: &str, level: u8) -> Result<BTreeSet<u16>, Error> {
        if !self.carves.contains_key(name) {
            let mut tables = Carves::new();
            match entries(fs, &format!("{ENEMY_DIR}/{name}.arc"), &[TYPE_HAGI])? {
                Read::Absent => {}
                Read::Malformed => self.skipped += 1,
                Read::Entries(found) => {
                    for e in found {
                        let Some(at) = e.name.windows(6).rposition(|w| w == b"hagi_s") else { continue };
                        let Some(digit) = e.name.get(at + 6).filter(|c| c.is_ascii_digit()) else {
                            self.skipped += 1;
                            continue;
                        };
                        let d = &e.data;
                        let mut items = BTreeSet::new();
                        for i in 0..80 {
                            let (Some(&rate), Some(item)) = (d.get(26 + i * 4), u16_at(d, 26 + i * 4 + 2)) else {
                                break;
                            };
                            if rate != 0 && rate != 255 && item != 0 {
                                items.insert(item);
                            }
                        }
                        tables.insert(digit - b'0', items);
                    }
                }
            }
            self.carves.insert(String::from(name), tables);
        }
        Ok(self.carves[name].get(&level).cloned().unwrap_or_default())
    }

    /// `RESULT_LIST`'s `bui_s<N>` tables: by N, each `mEmType` to the items of its first record, as the
    /// lookup `main+0x3a3874` finds it (the file by the quest's `mHagiLv`, the record by `mEmType`).
    fn bui_tables(&mut self, fs: &mut impl Romfs) -> Result<Breaks, Error> {
        let mut tables = Breaks::new();
        match entries(fs, RESULT_LIST, &[TYPE_BUI])? {
            Read::Absent => {}
            Read::Malformed => self.skipped += 1,
            Read::Entries(found) => {
                for e in found {
                    let Some(at) = e.name.windows(5).rposition(|w| w == b"bui_s") else { continue };
                    let Some(digit) = e.name.get(at + 5).filter(|c| c.is_ascii_digit()) else {
                        self.skipped += 1;
                        continue;
                    };
                    let count = u32_at(&e.data, 4).unwrap_or(0) as usize;
                    let mut records: BTreeMap<u16, BTreeSet<u16>> = BTreeMap::new();
                    for i in 0..count {
                        let Some(r) = e.data.get(8 + i * BUI_RECORD..8 + (i + 1) * BUI_RECORD) else { break };
                        let em = u16_at(r, 0).unwrap_or(0);
                        records.entry(em).or_insert_with(|| bui_record(r));
                    }
                    tables.insert(digit - b'0', records);
                }
            }
        }
        Ok(tables)
    }

    /// Areas of `m<folder>`'s area info that hold a fishing spot.
    fn fishing_spots(&mut self, fs: &mut impl Romfs, folder: u8) -> Result<BTreeSet<u8>, Error> {
        if !self.spots.contains_key(&folder) {
            let mut areas = BTreeSet::new();
            if let Read::Entries(found) = entries(fs, &format!("{MAP_DIR}/m{folder:02}.arc"), &[TYPE_SIS])? {
                for e in found {
                    let last = e.name.rsplit(|&b| b == b'\\').next().unwrap_or(&e.name);
                    // The area number: the first `a` followed by two digits (`m24a03d-info`).
                    let Some(area) = last.windows(3).find(|w| w[0] == b'a' && w[1].is_ascii_digit() && w[2].is_ascii_digit())
                    else {
                        continue;
                    };
                    let count = u32_at(&e.data, 0x18).unwrap_or(0) as usize;
                    if (0..count).any(|i| u16_at(&e.data, 0x1c + i * 28 + 16).is_some_and(|k| FISHING_SPOTS.contains(&k))) {
                        areas.insert((area[1] - b'0') * 10 + (area[2] - b'0'));
                    }
                }
            }
            self.spots.insert(folder, areas);
        }
        Ok(self.spots[&folder].clone())
    }

    fn gather(&mut self, fs: &mut impl Romfs, map: u8, pick: u8) -> Result<BTreeSet<u16>, Error> {
        if !self.gathering.contains_key(&map) {
            let mut tables = Gathering::new();
            match entries(fs, &format!("{MAP_DIR}/m{map:02}.arc"), &[TYPE_IPL])? {
                Read::Absent => {}
                Read::Malformed => self.skipped += 1,
                Read::Entries(found) => {
                    for e in found {
                        match ipl(&e.data) {
                            Some(items) => {
                                let key = e.name.rsplit(|&b| b == b'_').next().unwrap_or(&e.name).to_vec();
                                // A dict keeps the last entry of one key in the place of the first.
                                match tables.iter_mut().find(|(k, _)| *k == key) {
                                    Some(slot) => slot.1 = items,
                                    None => tables.push((key, items)),
                                }
                            }
                            None => self.skipped += 1,
                        }
                    }
                }
            }
            self.gathering.insert(map, tables);
        }
        let file: &[u8] = match pick {
            0 => b"easy",
            1 => b"low",
            2 => b"high",
            3 => b"tuto",
            4 => b"clct1",
            5 => b"clct2",
            6 => b"clct3",
            9 => b"g",
            _ => b"",
        };
        Ok(self.gathering[&map].iter().find(|(k, _)| k == file).map(|(_, v)| v.clone()).unwrap_or_default())
    }
}

/// One `rBui` record's items: u16 `mEmType`, 18 pairs {u8 code, u8 count}, 106 {u8 rate, u8 num, u16 item}.
/// Code 10..12 is capture, 20..62 a part break (writer `main+0x3a6f54`). A section starts after every earlier
/// pair's count + 1 and rolls until rate 255, as the lookup `main+0x354484` and the roll in `main+0x3828e8`
/// read it; only the first pair of a code is reached.
fn bui_record(r: &[u8]) -> BTreeSet<u16> {
    let mut items = BTreeSet::new();
    let mut seen = BTreeSet::new();
    let mut position = 0usize;
    for j in 0..18 {
        let (code, count) = (r[2 + j * 2], r[3 + j * 2] as usize);
        if code != 0 && position < 106 && seen.insert(code) {
            for k in position..106 {
                let at = 38 + k * 4;
                let (rate, item) = (r[at], u16::from_le_bytes([r[at + 2], r[at + 3]]));
                if rate == 255 {
                    break;
                }
                if rate != 0 && item != 0 {
                    items.insert(item);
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

/// One map gathering table: two point lists {u32 offset, u32 count} at 0x24 and 0x24 + size of
/// the first, each point's draws {u8 rate, u8, u16 item} ending at rate 255.
fn ipl(d: &[u8]) -> Option<BTreeSet<u16>> {
    let (c1, s1, c2) = (u32_at(d, 0x10)? as usize, u32_at(d, 0x14)? as usize, u32_at(d, 0x1c)? as usize);
    let mut items = BTreeSet::new();
    for (base, count) in [(0x24usize, c1), (0x24usize.checked_add(s1)?, c2)] {
        for i in 0..count {
            let (o, c) = (u32_at(d, base + i * 8)? as usize, u32_at(d, base + i * 8 + 4)? as usize);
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
        }
    }
    Some(items)
}

/// One fishing table row: the map and area it fishes in, its level and 20 rates.
struct Fish {
    map: u8,
    area: u8,
    level: u8,
    rates: [u8; 20],
}

/// `loc/arc/quest.arc`'s fishing table: f32, u32 count, count 24-byte rows {u8 map, u8 area, u8 kind,
/// u8 level, 20 rates}; a rate above 0 gives fish item 362 + index.
fn fish_table(fs: &mut impl Romfs) -> Result<Vec<Fish>, Error> {
    let Read::Entries(found) = entries(fs, QUEST_LIST, &[TYPE_FISH])? else { return Err(Error::QuestList) };
    let fish = found.first().ok_or(Error::QuestList)?;
    let d = &fish.data;
    let count = u32_at(d, 4).ok_or(Error::QuestList)? as usize;
    if d.len() != 8 + count * 24 {
        return Err(Error::QuestList);
    }
    Ok(d[8..]
        .chunks_exact(24)
        .map(|r| Fish { map: r[0], area: r[1], level: r[3], rates: r[4..24].try_into().unwrap() })
        .collect())
}

/// FNV-1a 64 over what decides the table: the builder's format and each listed file's
/// directory, name and size, in a fixed order whatever order the listing came in.
pub struct Fingerprint(u64);

impl Default for Fingerprint {
    fn default() -> Self {
        let mut f = Fingerprint(0xcbf2_9ce4_8422_2325);
        f.bytes(MAGIC);
        f.bytes(&VERSION.to_le_bytes());
        f.bytes(&CACHE_VERSION.to_le_bytes());
        f
    }
}

impl Fingerprint {
    fn bytes(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.0 ^= b as u64;
            self.0 = self.0.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    /// One directory's files as (name, size); sorted here.
    pub fn directory(&mut self, dir: &str, files: &mut [(String, u64)]) {
        files.sort();
        self.bytes(dir.as_bytes());
        self.bytes(&(files.len() as u64).to_le_bytes());
        for (name, size) in files.iter() {
            self.bytes(name.as_bytes());
            self.bytes(&[0]);
            self.bytes(&size.to_le_bytes());
        }
    }
    pub fn file(&mut self, path: &str, size: u64) {
        self.bytes(path.as_bytes());
        self.bytes(&[0]);
        self.bytes(&size.to_le_bytes());
    }
    pub fn value(&self) -> u64 {
        self.0
    }
}

/// The saved table: `WLQC`, u32 version, u64 fingerprint, u32 table length, then the table. The version is
/// part of the fingerprint and names the build rules, so a table saved under other rules is built again:
/// 2 adds the Definitive Edition stand-ins and areas (`definitive_edition`), 3 captures and part breaks (`RESULT_LIST`).
pub const CACHE_MAGIC: &[u8; 4] = b"WLQC";
pub const CACHE_VERSION: u32 = 3;
const CACHE_HEAD: usize = 20;

pub fn cache_bytes(fingerprint: u64, table: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(CACHE_HEAD + table.len());
    out.extend_from_slice(CACHE_MAGIC);
    out.extend_from_slice(&CACHE_VERSION.to_le_bytes());
    out.extend_from_slice(&fingerprint.to_le_bytes());
    out.extend_from_slice(&(table.len() as u32).to_le_bytes());
    out.extend_from_slice(table);
    out
}

/// The table inside a saved file, only for this fingerprint and with its whole length present.
pub fn cache_table(bytes: &[u8], fingerprint: u64) -> Option<&[u8]> {
    if bytes.get(..4)? != CACHE_MAGIC || u32_at(bytes, 4)? != CACHE_VERSION {
        return None;
    }
    let saved = u64::from_le_bytes(bytes.get(8..16)?.try_into().ok()?);
    let len = u32_at(bytes, 16)? as usize;
    (saved == fingerprint && bytes.len() == CACHE_HEAD + len).then(|| &bytes[CACHE_HEAD..])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::quests::Table;

    /// The built bytes back as quest -> seven item lists, by the format `finish` writes.
    fn decode(bytes: &[u8]) -> BTreeMap<u32, Vec<Vec<u16>>> {
        let n = u32_at(bytes, 8).unwrap() as usize;
        (0..n)
            .map(|i| {
                let (q, mut at) = (u32_at(bytes, 12 + i * 8).unwrap(), u32_at(bytes, 16 + i * 8).unwrap() as usize);
                let lists = (0..SOURCES)
                    .map(|_| {
                        let len = u16_at(bytes, at).unwrap() as usize;
                        let v = (0..len).map(|k| u16_at(bytes, at + 2 + k * 2).unwrap()).collect();
                        at += 2 + len * 2;
                        v
                    })
                    .collect();
                (q, lists)
            })
            .collect()
    }

    /// An in-memory RomFS whose "compressed" entries are stored as-is.
    #[derive(Default)]
    struct Files(BTreeMap<String, Vec<u8>>, u32);
    impl Romfs for Files {
        fn read(&mut self, path: &str, offset: u32, out: &mut [u8]) -> bool {
            let Some(f) = self.0.get(path) else { return false };
            let at = offset as usize;
            match f.get(at..at + out.len()) {
                Some(s) => {
                    out.copy_from_slice(s);
                    true
                }
                None => false,
            }
        }
        fn inflate(&mut self, packed: &[u8], out: &mut [u8]) -> bool {
            self.1 += 1;
            packed.len() == out.len() && {
                out.copy_from_slice(packed);
                true
            }
        }
    }
    fn arc(entries: &[(&str, u32, Vec<u8>)]) -> Vec<u8> {
        let mut out = Vec::from(&b"ARC\0"[..]);
        out.extend_from_slice(&17u16.to_le_bytes());
        out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
        out.extend_from_slice(&[0; 4]);
        let mut offset = 12 + entries.len() * ENTRY;
        let mut body = Vec::new();
        for (name, kind, data) in entries {
            let mut n = [0u8; 64];
            n[..name.len()].copy_from_slice(name.as_bytes());
            out.extend_from_slice(&n);
            out.extend_from_slice(&kind.to_le_bytes());
            out.extend_from_slice(&(data.len() as u32).to_le_bytes());
            out.extend_from_slice(&(data.len() as u32 | 0x4000_0000).to_le_bytes());
            out.extend_from_slice(&(offset as u32).to_le_bytes());
            offset += data.len();
            body.extend_from_slice(data);
        }
        out.extend_from_slice(&body);
        out
    }
    fn fish() -> Vec<u8> {
        let mut d = vec![0u8; 8];
        d[4] = 1;
        let mut row = [0u8; 24];
        row[0] = 1; // map
        row[3] = 0; // level
        row[4 + 2] = 5; // rate for fish 364
        d.extend_from_slice(&row);
        d
    }
    fn quest(id: u32, monster: u16) -> Vec<u8> {
        let mut m = vec![0u8; 213];
        m[12..16].copy_from_slice(&id.to_le_bytes());
        m[20] = 1; // map
        m[46] = 0; // hagi
        m[47] = 1; // pick: low
        m[100..102].copy_from_slice(&monster.to_le_bytes());
        let mut link = vec![0u8; 8 + 15 * 20];
        let name = b"rem_a";
        link[8 + 8 * 20 + 4..8 + 8 * 20 + 4 + name.len()].copy_from_slice(name);
        // One flag-1 frame of two rows: 1300 (weight 50) first, 1301 (weight 0, dead), then the end.
        let mut rem = vec![0u8; 24 + 16];
        rem[8] = 1;
        rem[9] = 3;
        rem[24..28].copy_from_slice(&[0x14, 0x05, 1, 50]);
        rem[28..32].copy_from_slice(&[0x15, 0x05, 1, 0]);
        rem[32..36].copy_from_slice(&[0, 0, 0, 255]);
        arc(&[("q\\data", TYPE_MIB, m), ("q\\link", TYPE_LINK, link), ("quest\\rem\\rem_a", TYPE_REM, rem)])
    }
    fn hagi() -> Vec<u8> {
        let mut d = vec![0u8; 26 + 80 * 4];
        d[26] = 10;
        d[28..30].copy_from_slice(&1302u16.to_le_bytes());
        d
    }
    fn ipl() -> Vec<u8> {
        let mut d = vec![0u8; 0x24 + 8 + 8];
        d[0x10] = 1; // one point in the first list
        d[0x14] = 8; // first list size
        d[0x24..0x28].copy_from_slice(&8u32.to_le_bytes());
        d[0x28] = 2; // two draws
        d[0x24 + 8] = 30;
        d[0x24 + 10..0x24 + 12].copy_from_slice(&1303u16.to_le_bytes());
        d[0x24 + 12] = 255;
        d
    }
    /// One `bui_s0` with a record for em007_00: capture 1400, then a break of 1401 and 1402 at rate 0.
    fn bui() -> Vec<u8> {
        let mut r = vec![0u8; BUI_RECORD];
        r[0] = 7;
        r[2..6].copy_from_slice(&[10, 1, 20, 2]);
        let row = |r: &mut Vec<u8>, k: usize, rate: u8, item: u16| {
            r[38 + k * 4] = rate;
            r[38 + k * 4 + 1] = 1;
            r[38 + k * 4 + 2..38 + k * 4 + 4].copy_from_slice(&item.to_le_bytes());
        };
        row(&mut r, 0, 100, 1400);
        row(&mut r, 1, 255, 0);
        row(&mut r, 2, 60, 1401);
        row(&mut r, 3, 0, 1402);
        row(&mut r, 4, 255, 0);
        let mut d = vec![0u8; 8];
        d[..4].copy_from_slice(&2.0f32.to_le_bytes());
        d[4] = 1;
        d.extend_from_slice(&r);
        d
    }
    fn romfs() -> Files {
        let mut f = Files::default();
        f.0.insert(QUEST_LIST.into(), arc(&[("fish", TYPE_FISH, fish())]));
        f.0.insert(format!("{QUEST_DIR}/q0000101.arc"), quest(101, 7));
        f.0.insert(format!("{QUEST_DIR}/q0000102.arc"), quest(102, 0));
        f.0.insert(format!("{ENEMY_DIR}/em007_00.arc"), arc(&[("em\\hagi_s0", TYPE_HAGI, hagi())]));
        f.0.insert(format!("{MAP_DIR}/m01.arc"), arc(&[("m01\\m01_low", TYPE_IPL, ipl())]));
        f.0.insert(RESULT_LIST.into(), arc(&[("quest\\bui\\bui_s0", TYPE_BUI, bui())]));
        f
    }

    #[test]
    fn builds_every_source_in_steps() {
        let mut fs = romfs();
        let names = ["q0000102.arc", "gq.arc", "q0000101.arc", "q0000101.arc"].map(String::from);
        let mut b = Builder::new(names);
        assert_eq!(b.total(), 2, "only q*.arc, once each");
        assert_eq!(b.step(&mut fs, 1), Ok(false));
        assert_eq!(b.step(&mut fs, 1), Ok(true));
        assert_eq!(b.skipped, 0);
        let bytes = b.finish();
        assert_eq!(Table::parse(&bytes).map(|t| t.len()), Some(2));
        let t = decode(&bytes);
        assert_eq!(t[&101], [vec![1300], vec![1300], vec![1302, 1400, 1401], vec![], vec![], vec![1303], vec![364]]);
        assert_eq!(t[&102][2], Vec::<u16>::new(), "no monster, no carves");
    }

    #[test]
    fn a_bui_section_starts_after_every_earlier_pair_and_only_its_first_code_is_reached() {
        let mut r = vec![0u8; BUI_RECORD];
        // An empty pair before the break still moves its start by one; the second 20 is never looked up.
        r[2..10].copy_from_slice(&[10, 1, 0, 0, 20, 1, 20, 1]);
        for (k, rate, item) in [(0, 50u8, 1u16), (1, 255, 0), (2, 0, 9), (3, 40, 2), (4, 255, 0), (5, 30, 3), (6, 255, 0)] {
            r[38 + k * 4] = rate;
            r[38 + k * 4 + 2..38 + k * 4 + 4].copy_from_slice(&item.to_le_bytes());
        }
        assert_eq!(bui_record(&r).into_iter().collect::<Vec<_>>(), [1, 2]);
    }

    #[test]
    fn an_intruders_captures_and_breaks_count_as_chance() {
        let mut fs = romfs();
        let mut q = quest(104, 0);
        let mib_at = 12 + 3 * ENTRY;
        // Slot 3 holds em007; mStrayRand 50 and its slot chance 50 make it an intruder.
        q[mib_at + 100 + 13 * 2..mib_at + 102 + 13 * 2].copy_from_slice(&7u16.to_le_bytes());
        q[mib_at + 204] = 50;
        q[mib_at + 204 + 6] = 50;
        fs.0.insert(format!("{QUEST_DIR}/q0000104.arc"), q);
        let mut b = Builder::new([String::from("q0000104.arc")]);
        assert_eq!(b.step(&mut fs, 1), Ok(true));
        let t = decode(&b.finish());
        assert_eq!((t[&104][2].clone(), t[&104][4].clone()), (vec![], vec![1302, 1400, 1401]));
    }

    /// Area info with one point of `kind` (`rStageAreaInfo` v6: points from +0x1c, kind at +16).
    fn sis(kind: u16) -> Vec<u8> {
        let mut d = vec![0u8; 0x1c + 28 + 12];
        d[..4].copy_from_slice(b"SIS\0");
        d[0x18] = 1;
        d[0x1c + 16..0x1c + 18].copy_from_slice(&kind.to_le_bytes());
        d
    }

    #[test]
    fn a_definitive_edition_quest_takes_its_monster_and_area_only_with_its_stand_in() {
        let mut fs = romfs();
        // Quest 11491 names Kushala (0x18) on the Fortress (26); the mod spawns Gogmazios (0x59) in its m28.
        let mut q = quest(11491, 0x18);
        let mib_at = 12 + 3 * ENTRY;
        q[mib_at + 20] = 26;
        fs.0.insert(format!("{QUEST_DIR}/q0011491.arc"), q);
        let mut gog = hagi();
        gog[28..30].copy_from_slice(&2977u16.to_le_bytes());
        fs.0.insert(format!("{ENEMY_DIR}/em089_00.arc"), arc(&[("em\\hagi_s0", TYPE_HAGI, gog)]));
        fs.0.insert(format!("{ENEMY_DIR}/em024_00.arc"), arc(&[("em\\hagi_s0", TYPE_HAGI, hagi())]));
        let mut ipl28 = ipl();
        ipl28[0x24 + 10..0x24 + 12].copy_from_slice(&1716u16.to_le_bytes());
        fs.0.insert(format!("{MAP_DIR}/m26.arc"), arc(&[("m26\\m26_low", TYPE_IPL, ipl())]));
        fs.0.insert(
            format!("{MAP_DIR}/m28.arc"),
            arc(&[("m26d\\m26d_low", TYPE_IPL, ipl28), ("stage\\m26d\\m26a00d\\m26a00d-info", TYPE_SIS, sis(1))]),
        );
        let mut fish = fish();
        fish[8] = 26; // the fishing row now fishes in the Fortress, area 0
        fs.0.insert(QUEST_LIST.into(), arc(&[("fish", TYPE_FISH, fish)]));
        let build = |fs: &mut Files| {
            let mut b = Builder::new([String::from("q0011491.arc")]);
            assert_eq!(b.step(fs, 1), Ok(true));
            decode(&b.finish())[&11491].clone()
        };
        let swapped = build(&mut fs);
        assert_eq!(swapped[2], [2977], "Gogmazios' carves, not Kushala's");
        assert_eq!(swapped[5], [1716], "its own area's gathering");
        assert_eq!(swapped[6], Vec::<u16>::new(), "no fishing spot in that area");
        // The same quest naming another boss is not the mod's layout: the game's rules hold.
        let mut other = quest(11491, 7);
        other[mib_at + 20] = 26;
        fs.0.insert(format!("{QUEST_DIR}/q0011491.arc"), other);
        let plain = build(&mut fs);
        assert_eq!((plain[2].clone(), plain[5].clone(), plain[6].clone()), (vec![1302, 1400, 1401], vec![1303], vec![364]));
    }

    #[test]
    fn a_missing_quest_list_or_a_failed_unpack_stops_the_build() {
        let mut fs = romfs();
        fs.0.remove(QUEST_LIST);
        assert_eq!(Builder::new([String::from("q0000101.arc")]).step(&mut fs, 1), Err(Error::QuestList));
        struct Broken(Files);
        impl Romfs for Broken {
            fn read(&mut self, p: &str, o: u32, out: &mut [u8]) -> bool {
                self.0.read(p, o, out)
            }
            fn inflate(&mut self, _: &[u8], _: &mut [u8]) -> bool {
                false
            }
        }
        assert_eq!(Builder::new([String::from("q0000101.arc")]).step(&mut Broken(romfs()), 1), Err(Error::Inflate));
    }

    #[test]
    fn an_unreadable_quest_is_skipped_and_counted() {
        let mut fs = romfs();
        fs.0.insert(format!("{QUEST_DIR}/q0000103.arc"), b"ARC\0\x10\0".to_vec());
        let mut b = Builder::new(["q0000101.arc", "q0000103.arc"].map(String::from));
        assert_eq!(b.step(&mut fs, 8), Ok(true));
        assert_eq!(b.skipped, 1);
        assert!(decode(&b.finish()).contains_key(&101));
    }

    #[test]
    fn the_cache_holds_only_its_own_fingerprint_and_length() {
        let table = Builder::new(core::iter::empty()).finish();
        let saved = cache_bytes(7, &table);
        assert_eq!(cache_table(&saved, 7), Some(&table[..]));
        assert_eq!(cache_table(&saved, 8), None);
        assert_eq!(cache_table(&saved[..saved.len() - 1], 7), None);
        let mut a = Fingerprint::default();
        a.directory(QUEST_DIR, &mut [("q2.arc".into(), 5), ("q1.arc".into(), 4)]);
        let mut b = Fingerprint::default();
        b.directory(QUEST_DIR, &mut [("q1.arc".into(), 4), ("q2.arc".into(), 5)]);
        assert_eq!(a.value(), b.value(), "listing order does not matter");
        let mut c = Fingerprint::default();
        c.directory(QUEST_DIR, &mut [("q1.arc".into(), 4), ("q2.arc".into(), 6)]);
        assert_ne!(a.value(), c.value(), "a size change does");
    }
}
